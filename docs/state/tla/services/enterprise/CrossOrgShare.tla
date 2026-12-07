---- MODULE CrossOrgShare ------------------------------------------------------
\* Enterprise layer: a share from resource org B to a person, or to a team of
\* a sibling org. Three orgs (B owns the resource, A and C are siblings), two
\* people (p1 is a member of A only; p2 is a member of A and C and may join
\* B), one team tA of A. One share row on one resource is followed at a time.
\* It extends ResourceShare.tla (same roles, same "ask again at every access,
\* nothing is written when a fact changes") and GuestSettle.tla (its
\* OrgSharesGoneWhenUnlinked becomes NoShareAfterLeave here).
\*
\* Authorities, each read where it is used and never copied:
\* - the enterprise, through the view B holds: which siblings are Joined,
\*   each sibling's sharing_in and directory policy, which people each
\*   sibling lists, and whether a person is Removed. B applies one newer
\*   view at a time; an older one is dropped (by revision, not modelled).
\*   Whether that view is within its maximum age is `bFresh`;
\* - B itself: its sharing_out, its own members, and the share rows;
\* - the visitor's home org: the statement that names the person and the
\*   teams of that org they are in. B believes a statement only for people
\*   its view lists under the signer, and only for the signer's own teams.
\*
\* The approved rule for a policy change: an org LEAVING ends shares; a rule
\* turned Off ends nothing and refuses access while it is Off.
EXTENDS Naturals

CONSTANTS MaxChanges

\* Design choices; a negative control is one edit.
CheckJoinedAtGrant == TRUE       \* FALSE: share with a team of an org that has left
CheckSharingOutAtGrant == TRUE   \* FALSE: share out while B's sharing_out is Off
CheckSharingInAtGrant == TRUE    \* FALSE: share with an org whose sharing_in is Off
DecideGrantAtWrite == TRUE       \* FALSE: write what an older view admitted
CheckJoinedAtAccess == TRUE      \* FALSE: admit a visitor from an org that has left
CheckSharingOutAtAccess == TRUE  \* FALSE: sharing_out Off stops new shares only
CheckSharingInAtAccess == TRUE   \* FALSE: sharing_in Off stops new shares only
LeaveEndsTeamShares == TRUE      \* FALSE: a left org's team keeps its share
LeaveEndsPersonShares == TRUE    \* FALSE: a person with no path left keeps a share
CheckListedBySigner == TRUE      \* FALSE: an org vouches for someone it does not list
CheckActiveAtAccess == TRUE      \* FALSE: a Removed person still visits
PersonShareReachesMember == TRUE \* FALSE: a person share is lost when they join B
TeamIsOrgQualified == TRUE       \* FALSE: any org's statement can claim a team of A
CheckRole == TRUE                \* FALSE: a read share drives a turn
ChargeResourceOrg == TRUE        \* FALSE: the visitor's home org is charged
QualifyBySigner == TRUE          \* FALSE: a visitor's turn is recorded as B's own person
NeededRowsSurviveHiding == TRUE  \* FALSE: a Hidden org's rows leave B's view (as written)
TeamNeedsCoverMembers == TRUE    \* FALSE: B's needs name people only, not team members
HidingKeepsRows == TRUE          \* FALSE: hiding an org ends shares to it
OnlyOwnerShares == TRUE          \* FALSE: a visitor with a share grants or revokes
CheckFreshAtGrant == TRUE        \* FALSE: write a cross-org grant on a view past its age

VARIABLES
  joinedA, \* B's view: A is Joined (FALSE = Leaving, Left or removed)
  inA,     \* B's view: A's sharing_in is On
  inC,     \* B's view: C's sharing_in is On
  hidA,    \* B's view: A's directory policy is Hidden
  p2A,     \* B's view: A lists p2 as a member
  p2Gone,  \* B's view: p2's standing is Removed
  outB,    \* B's own fact: sharing_out is On
  p2B,     \* B's own fact: p2 is a member of B
  changes, \* how many view advances and own-fact changes have happened
  bFresh,  \* B's view is within its maximum age
  share,   \* the share row                        owner: B's grant store
  hold,    \* subject of a grant admitted and not yet written
  broke    \* ghost: the first step that broke a rule

vars == <<joinedA, inA, inC, hidA, p2A, p2Gone, outB, p2B, changes, bFresh, share,
          hold, broke>>

People == {"p1", "p2"}
Siblings == {"A", "C"}
Subjects == People \cup {"tA"}
Roles == {"read", "comment", "use"}
Actors == {"owner", "visitor"}

Rank(r) == CASE r = "read" -> 1 [] r = "comment" -> 2 [] r = "use" -> 3
Covers(have, want) == Rank(want) <= Rank(have)

NoShare == [subj |-> "none", role |-> "read", past |-> FALSE]
Live == share.subj # "none" /\ ~share.past

\* A statement a sibling signs: the person, and whether it says they are in
\* the signer's team named tA. Every combination is tried, the false ones too.
Visits == [org : Siblings, person : People, team : BOOLEAN]

\* ---- facts, as B's held view and B's own records give them ----

Joined(o) == o = "C" \/ joinedA
SharingIn(o) == IF o = "A" THEN inA ELSE inC
Hidden(o) == o = "A" /\ hidA
Lists(o, p) == IF o = "A" THEN (p = "p1" \/ p2A) ELSE p = "p2"
Active(p) == ~(p = "p2" /\ p2Gone)
MemberB(p) == p = "p2" /\ p2B

\* ---- the rules, written once as the design means them ----

\* Both sharing rules toward sibling o, at this moment.
BothRules(o) == Joined(o) /\ outB /\ SharingIn(o)

\* A grant to subject s is cross-org unless s is one of B's own members.
CrossOrg(s) == s = "tA" \/ ~MemberB(s)
GrantRule(s) ==
  IF s = "tA" THEN BothRules("A")
  ELSE \E o \in Siblings : Lists(o, s) /\ BothRules(o)

\* A person still has a path to B: they are B's member, or a Joined sibling
\* with sharing_in On lists them.
PersonPath(p) ==
  MemberB(p) \/ \E o \in Siblings : Joined(o) /\ SharingIn(o) /\ Lists(o, p)

\* The same, once sibling `gone` has left.
PathWithout(gone, p) ==
  MemberB(p) \/ \E o \in Siblings \ {gone} : Joined(o) /\ SharingIn(o) /\ Lists(o, p)

\* The home org vouches for the person, and B's view agrees.
Vouched(v) == Joined(v.org) /\ Lists(v.org, v.person) /\ Active(v.person)
Reaches(v) ==
  \/ share.subj = v.person
  \/ share.subj = "tA" /\ v.org = "A" /\ v.team
Truth(v, want) ==
  Live /\ Covers(share.role, want) /\ Reaches(v) /\ Vouched(v)
  /\ outB /\ SharingIn(v.org)

\* ---- what B checks ----

\* B's `needs`: the people B shares with, and the members of a team of a
\* sibling that B shares with.
Needed(o, p) ==
  \/ share.subj = p
  \/ share.subj = "tA" /\ o = "A" /\ TeamNeedsCoverMembers

\* Membership rows B's view holds. A Listed org's rows all come. A Hidden
\* org's rows come only for the people in B's `needs`.
Sees(o, p) ==
  Lists(o, p) /\ (~Hidden(o) \/ (NeededRowsSurviveHiding /\ Needed(o, p)))

\* A visitor's read, comment or use, asked again at every access.
Decide(v, want) ==
  /\ Live
  /\ (~CheckRole \/ Covers(share.role, want))
  /\ \/ share.subj = v.person
     \/ share.subj = "tA" /\ v.team /\ (~TeamIsOrgQualified \/ v.org = "A")
  /\ (~CheckJoinedAtAccess \/ Joined(v.org))
  /\ (~CheckListedBySigner \/ Sees(v.org, v.person))
  /\ (~CheckActiveAtAccess \/ Active(v.person))
  /\ (~CheckSharingOutAtAccess \/ outB)
  /\ (~CheckSharingInAtAccess \/ SharingIn(v.org))

\* The same row, reached by its person signed in to B as B's own member.
\* No sharing rule is asked: nothing crosses an org.
MemberDecide(p, want) ==
  /\ Live /\ Covers(share.role, want)
  /\ PersonShareReachesMember
  /\ share.subj = p /\ MemberB(p) /\ Active(p)

\* What B asks before it writes a share row.
Admit(s) ==
  IF s = "tA"
  THEN /\ (~CheckJoinedAtGrant \/ joinedA)
       /\ (~CheckSharingOutAtGrant \/ outB)
       /\ (~CheckSharingInAtGrant \/ inA)
  ELSE /\ Active(s)
       /\ \/ MemberB(s)
          \/ /\ (~CheckSharingOutAtGrant \/ outB)
             /\ \E o \in Siblings :
                  /\ Lists(o, s)
                  /\ (~CheckJoinedAtGrant \/ Joined(o))
                  /\ (~CheckSharingInAtGrant \/ SharingIn(o))

MayShare(x) == ~OnlyOwnerShares \/ x = "owner"

Payer(v) == IF ChargeResourceOrg THEN "B" ELSE v.org
Principal(v) == IF QualifyBySigner THEN <<v.org, v.person>> ELSE <<"B", v.person>>

Init ==
  /\ joinedA = TRUE /\ inA = TRUE /\ inC = TRUE /\ hidA = FALSE
  /\ p2A = TRUE /\ p2Gone = FALSE /\ outB = TRUE /\ p2B = FALSE
  /\ changes = 0 /\ bFresh = TRUE /\ share = NoShare /\ hold = "none"
  /\ broke = "none"

View == <<joinedA, inA, inC, hidA, p2A, p2Gone, bFresh>>
Own == <<outB, p2B>>

\* ---- B's grant store ----

\* Someone asks to share with s. B admits it against the view it holds.
BeginGrant(x, s) ==
  /\ MayShare(x) = TRUE /\ share = NoShare /\ hold = "none" /\ Admit(s) = TRUE
  /\ hold' = s
  /\ broke' = IF x # "owner" THEN "reshare" ELSE broke
  /\ UNCHANGED <<View, Own, changes, share>>

\* The row is written. B decides again in the transaction that writes it,
\* against the view it holds then; a grant the newer view refuses is dropped.
\* A cross-org grant is written only while that view is within its maximum
\* age; on an aged view it is dropped too.
FreshFor(s) == ~CheckFreshAtGrant \/ bFresh \/ ~CrossOrg(s)
CommitGrant(r) ==
  /\ hold # "none"
  /\ hold' = "none"
  /\ IF (FreshFor(hold) /\ (~DecideGrantAtWrite \/ Admit(hold))) = TRUE
     THEN /\ share' = [subj |-> hold, role |-> r, past |-> FALSE]
          /\ broke' = CASE CrossOrg(hold) /\ ~bFresh -> "stale"
                        [] CrossOrg(hold) /\ ~GrantRule(hold) -> "grant"
                        [] OTHER -> broke
     ELSE UNCHANGED <<share, broke>>
  /\ UNCHANGED <<View, Own, changes>>

Revoke(x) ==
  /\ MayShare(x) = TRUE /\ share # NoShare
  /\ share' = NoShare
  /\ broke' = IF x # "owner" THEN "reshare" ELSE broke
  /\ UNCHANGED <<View, Own, changes, hold>>

\* The clock passes the share's end time. Nothing is written.
Expire ==
  /\ Live
  /\ share' = [share EXCEPT !.past = TRUE]
  /\ UNCHANGED <<View, Own, changes, hold, broke>>

\* ---- B's view advances ----

Step == changes < MaxChanges /\ changes' = changes + 1

\* B applies a view where A is not Joined. In the same write it ends the
\* shares whose subject has no path left.
LeaveA ==
  /\ Step /\ joinedA /\ joinedA' = FALSE
  /\ share' =
       IF \/ LeaveEndsTeamShares /\ share.subj = "tA"
          \/ /\ LeaveEndsPersonShares /\ share.subj \in People
             /\ ~(MemberB(share.subj) \/ (inC /\ Lists("C", share.subj)))
       THEN NoShare ELSE share
  /\ broke' =
       IF /\ share'.subj # "none" /\ ~share'.past
          /\ \/ share'.subj = "tA"
             \/ share'.subj \in People /\ ~PathWithout("A", share'.subj)
       THEN "leave" ELSE broke
  /\ UNCHANGED <<inA, inC, hidA, p2A, p2Gone, bFresh, Own, hold>>

\* A sibling turns sharing_in Off or On. The row stays.
SetInA(b) ==
  /\ Step /\ inA # b /\ inA' = b
  /\ UNCHANGED <<joinedA, inC, hidA, p2A, p2Gone, bFresh, Own, share, hold, broke>>

SetInC(b) ==
  /\ Step /\ inC # b /\ inC' = b
  /\ UNCHANGED <<joinedA, inA, hidA, p2A, p2Gone, bFresh, Own, share, hold, broke>>

\* A turns Hidden: discovery stops, nothing else.
HideA ==
  /\ Step /\ ~hidA /\ hidA' = TRUE
  /\ share' = IF HidingKeepsRows \/ ~(share.subj \in {"p1", "tA"}) THEN share ELSE NoShare
  /\ broke' = IF share' # share THEN "hide" ELSE broke
  /\ UNCHANGED <<joinedA, inA, inC, p2A, p2Gone, bFresh, Own, hold>>

\* p2 stops being a member of A. C still lists them.
P2LeavesA ==
  /\ Step /\ p2A /\ p2A' = FALSE
  /\ UNCHANGED <<joinedA, inA, inC, hidA, p2Gone, bFresh, Own, share, hold, broke>>

\* The enterprise removes p2.
RemoveP2 ==
  /\ Step /\ ~p2Gone /\ p2Gone' = TRUE
  /\ UNCHANGED <<joinedA, inA, inC, hidA, p2A, bFresh, Own, share, hold, broke>>

\* B's view passes its maximum age, or a fresh copy of it arrives. Neither
\* counts as a change.
FreshFlips ==
  /\ bFresh' = ~bFresh
  /\ UNCHANGED <<joinedA, inA, inC, hidA, p2A, p2Gone, Own, changes, share,
                 hold, broke>>

\* ---- B's own facts, effective at once ----

SetOutB(b) ==
  /\ Step /\ outB # b /\ outB' = b
  /\ UNCHANGED <<View, p2B, share, hold, broke>>

P2JoinsB ==
  /\ Step /\ ~p2B /\ p2B' = TRUE
  /\ UNCHANGED <<View, outB, share, hold, broke>>

\* ---- access ----

\* A visitor reads, comments or uses; a member of B does. Nothing is
\* written: the rules below hold for every attempt in every state. A
\* decision is compared with TRUE so the checker takes it as one value.
Visit(v, want) == Decide(v, want) = TRUE /\ UNCHANGED vars
MemberAccess(p, want) == MemberDecide(p, want) = TRUE /\ UNCHANGED vars

\* A visitor with a use share drives a turn. B pays, and the usage row
\* names the visitor as their home org signed them.
Drive(v) ==
  /\ Decide(v, "use") = TRUE
  /\ broke' = IF Payer(v) # "B" \/ Principal(v) # <<v.org, v.person>>
              THEN "pay" ELSE broke
  /\ UNCHANGED <<View, Own, changes, share, hold>>

\* ---- rules ----

GrantNeedsBothRules == broke # "grant"

\* No cross-org grant is written while B's view is past its maximum age.
GrantNeedsFreshView == broke # "stale"

AccessNeedsBothRulesNow ==
  \A v \in Visits, w \in Roles : Decide(v, w) => BothRules(v.org)

NoShareAfterLeave == broke # "leave" /\ (share.subj = "tA" => joinedA)

PersonShareFollowsThePerson ==
  (Live /\ share.subj \in People) =>
    /\ \A v \in Visits :
         Decide(v, "read") =>
           (v.person = share.subj /\ Lists(v.org, v.person) /\ Active(v.person))
    /\ \A v \in Visits :
         (v.person = share.subj /\ Vouched(v) /\ BothRules(v.org)) => Decide(v, "read")
    /\ \A p \in People :
         MemberDecide(p, "read") <=> (p = share.subj /\ MemberB(p) /\ Active(p))

TeamShareStaysWithItsOrg ==
  \A v \in Visits : (share.subj = "tA" /\ Decide(v, "read")) => (v.org = "A" /\ v.team)

RoleRespected ==
  /\ \A v \in Visits, w \in Roles : Decide(v, w) => Covers(share.role, w)
  /\ \A p \in People, w \in Roles : MemberDecide(p, w) => Covers(share.role, w)

ResourceOrgPays == broke # "pay"

HidingKeepsShares ==
  /\ broke # "hide"
  /\ \A v \in Visits, w \in Roles : (Hidden(v.org) /\ Truth(v, w)) => Decide(v, w)

NoResharing == broke # "reshare"

TypeOK ==
  /\ joinedA \in BOOLEAN /\ inA \in BOOLEAN /\ inC \in BOOLEAN /\ hidA \in BOOLEAN
  /\ p2A \in BOOLEAN /\ p2Gone \in BOOLEAN /\ outB \in BOOLEAN /\ p2B \in BOOLEAN
  /\ changes \in 0..MaxChanges /\ bFresh \in BOOLEAN
  /\ share \in [subj : Subjects \cup {"none"}, role : Roles, past : BOOLEAN]
  /\ hold \in Subjects \cup {"none"}
  /\ broke \in {"none", "grant", "stale", "leave", "hide", "pay", "reshare"}

\* A run stops at its first broken rule, so a negative control checks the
\* remaining rules on healthy states only.
Healthy ==
  /\ broke = "none"
  /\ AccessNeedsBothRulesNow /\ NoShareAfterLeave /\ PersonShareFollowsThePerson
  /\ TeamShareStaysWithItsOrg /\ RoleRespected /\ HidingKeepsShares

Next ==
  /\ Healthy = TRUE
  /\ \/ \E x \in Actors : Revoke(x) \/ \E s \in Subjects : BeginGrant(x, s)
     \/ \E r \in Roles : CommitGrant(r)
     \/ Expire \/ FreshFlips \/ LeaveA \/ HideA \/ P2LeavesA \/ RemoveP2 \/ P2JoinsB
     \/ \E b \in BOOLEAN : SetInA(b) \/ SetInC(b) \/ SetOutB(b)
     \/ \E v \in Visits : Drive(v) \/ \E w \in Roles : Visit(v, w)
     \/ \E p \in People, w \in Roles : MemberAccess(p, w)

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
FromA(p) == [org |-> "A", person |-> p, team |-> FALSE]
FromC(p) == [org |-> "C", person |-> p, team |-> FALSE]
NoShareKeptAfterLeave == ~(~joinedA /\ Live /\ share.subj = "p2")
NoVisitFromOtherSibling == ~(~joinedA /\ Decide(FromC("p2"), "use"))
NoRowWhileRuleOff == ~(Live /\ share.subj = "p1" /\ ~inA)
NoMemberAccessWhileOutOff == ~(~outB /\ MemberDecide("p2", "read"))
NoGrantOvertakenByView == ~(hold # "none" /\ ~Admit(hold))
NoAccessWhileHidden == ~(hidA /\ Decide(FromA("p1"), "read"))
NoTeamAccess ==
  ~(share.subj = "tA" /\ Decide([org |-> "A", person |-> "p1", team |-> TRUE], "use"))
NoTeamAccessWhileHidden ==
  ~(hidA /\ share.subj = "tA" /\ Decide([org |-> "A", person |-> "p1", team |-> TRUE], "read"))
NoRemovedVisitorRefused ==
  ~(p2Gone /\ Live /\ share.subj = "p2" /\ ~Decide(FromC("p2"), "read") /\ inC /\ outB)
NoExpiredRow == ~share.past
NoRowForRemovedPerson == ~(p2Gone /\ Live /\ share.subj = "p2")
NoGrantRefusedAsStale == ~(hold # "none" /\ ~bFresh /\ CrossOrg(hold))
NoRowWithoutPath == ~(Live /\ share.subj \in People /\ ~PersonPath(share.subj))

Witness == TRUE
=============================================================================
